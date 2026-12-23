-- SPDX-License-Identifier: Apache-2.0
-- Copyright (c) Viacheslav Shynkarenko

CREATE TABLE [dbo].[Customers] (
    [Id] INT IDENTITY(1,1) NOT NULL,
    [Full Name] NVARCHAR(200) NOT NULL,
    CONSTRAINT [PK_Customers] PRIMARY KEY CLUSTERED ([Id])
)
GO

CREATE NONCLUSTERED INDEX [IX_Customers_Name] ON [dbo].[Customers] ([Full Name])
GO

CREATE PROCEDURE [dbo].[RenameCustomer]
    @Id INT,
    @Name NVARCHAR(200)
AS
BEGIN
    SET NOCOUNT ON;
    UPDATE [dbo].[Customers] SET [Full Name] = @Name WHERE [Id] = @Id;
END
GO

CREATE OR ALTER VIEW dbo.CustomerNames AS SELECT [Full Name] AS Name FROM dbo.Customers
GO
